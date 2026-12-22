//! What Auto reads of a decoded message: the station that sends it, whether it goes to the shack,
//! and whether it ends a QSO.

use wsjt_rust_qso::Activity;
use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage, NonstandardFields, PayloadFields,
};

#[cfg(test)]
mod tests;

/// The callsign of the station that sends a message, as ranking names it ('CL-039-02').
pub(crate) fn sender(message: &DecodedMessage) -> Option<String> {
    match message.fields.as_ref()? {
        PayloadFields::FreeText(_) | PayloadFields::Telemetry(_) => None,
        PayloadFields::Standard(f) => field_callsign(&f.from_callsign),
        PayloadFields::RttyRoundup(f) => field_callsign(&f.from_callsign),
        PayloadFields::FieldDay(f) => field_callsign(&f.from_callsign),
        PayloadFields::EuVhf(f) => field_callsign(&f.from_callsign),
        PayloadFields::Dxpedition(f) => field_callsign(&f.hashed_callsign),
        PayloadFields::Nonstandard(f) => field_callsign(nonstandard_ends(f).0),
    }
}

/// Whether a message goes to a callsign; a DXpedition message goes to two.
pub(crate) fn goes_to(message: &DecodedMessage, callsign: &str) -> bool {
    let callsign = plain(callsign);
    let is = |field: &CallsignField| field_callsign(field).is_some_and(|to| to == callsign);
    match &message.fields {
        None | Some(PayloadFields::FreeText(_) | PayloadFields::Telemetry(_)) => false,
        Some(PayloadFields::Standard(f)) => is(&f.to_callsign),
        Some(PayloadFields::RttyRoundup(f)) => is(&f.to_callsign),
        Some(PayloadFields::FieldDay(f)) => is(&f.to_callsign),
        Some(PayloadFields::EuVhf(f)) => is(&f.to_callsign),
        Some(PayloadFields::Dxpedition(f)) => is(&f.first_callsign) || is(&f.second_callsign),
        Some(PayloadFields::Nonstandard(f)) => nonstandard_ends(f).1.is_some_and(is),
    }
}

/// Whether a message to the shack's callsign is one that completes a QSO when it is counted
/// ('CL-010-02'): the 73, and under the Hound the Fox's RR73.
pub(crate) fn completes(message: &DecodedMessage, callsign: &str, activity: Activity) -> bool {
    if !goes_to(message, callsign) {
        return false;
    }
    let word = match &message.fields {
        // Its first callsign is the one that gets the RR73.
        Some(PayloadFields::Dxpedition(f)) => {
            let first = field_callsign(&f.first_callsign);
            if first.as_deref() == Some(plain(callsign).as_str()) {
                "RR73"
            } else {
                ""
            }
        }
        _ => message.content.split_whitespace().last().unwrap_or(""),
    };
    if activity == Activity::Hound {
        word == "RR73"
    } else {
        word == "73"
    }
}

/// A callsign without the angle brackets of a hashed one, in capitals.
pub(crate) fn plain(callsign: &str) -> String {
    callsign
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_ascii_uppercase()
}

/// A standard callsign: the standard call of Protocol.md 1.3.1, with or without /R or /P, as the
/// QSO's messages take it ('CL-039-05').
pub(crate) fn is_standard_callsign(text: &str) -> bool {
    let text = text
        .strip_suffix("/R")
        .or_else(|| text.strip_suffix("/P"))
        .unwrap_or(text);
    let bytes = text.as_bytes();
    if !(3..=6).contains(&bytes.len()) || bytes[0] == b'Q' {
        return false;
    }
    let Some(area) = bytes.iter().rposition(u8::is_ascii_digit) else {
        return false;
    };
    let (before, after) = (&bytes[..area], &bytes[area + 1..]);
    (1..=2).contains(&area)
        && before
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && before.iter().any(u8::is_ascii_uppercase)
        && (1..=3).contains(&after.len())
        && after.iter().all(u8::is_ascii_uppercase)
}

/// The sender of a nonstandard message and the field it goes to; a CQ goes to none.
fn nonstandard_ends(fields: &NonstandardFields) -> (&CallsignField, Option<&CallsignField>) {
    let (full, hashed) = (&fields.full_callsign, &fields.hashed_callsign);
    if fields.cq {
        (full, None)
    } else if fields.hash_second {
        (hashed, Some(full))
    } else {
        (full, Some(hashed))
    }
}

/// The callsign of a field; none for a token and for a hash that is not resolved.
fn field_callsign(field: &CallsignField) -> Option<String> {
    if field.callsign_kind == CallsignFieldKind::IsToken {
        return None;
    }
    let callsign = plain(field.text.as_deref()?);
    (!callsign.is_empty() && !callsign.contains("...")).then_some(callsign)
}
