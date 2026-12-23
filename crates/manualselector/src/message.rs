//! The station a decoded message calls.

use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage, NonstandardFields, PayloadFields,
};

#[cfg(test)]
mod tests;

/// The callsign of the station a CallStation with this message calls; none where the message names
/// no other station for the QSO ('CL-010-01').
pub(crate) fn called_callsign(message: &DecodedMessage) -> Option<String> {
    match message.fields.as_ref()? {
        PayloadFields::FreeText(_) | PayloadFields::Telemetry(_) | PayloadFields::Dxpedition(_) => {
            None
        }
        PayloadFields::Standard(f) => callsign(&f.from_callsign),
        PayloadFields::RttyRoundup(f) => callsign(&f.from_callsign),
        PayloadFields::FieldDay(f) => callsign(&f.from_callsign),
        PayloadFields::EuVhf(f) => callsign(&f.from_callsign),
        PayloadFields::Nonstandard(f) => callsign(nonstandard_sender(f)),
    }
}

fn nonstandard_sender(fields: &NonstandardFields) -> &CallsignField {
    if !fields.cq && fields.hash_second {
        &fields.hashed_callsign
    } else {
        &fields.full_callsign
    }
}

/// The callsign of a field, without the angle brackets of a hashed one; none for a token and for a
/// hash that is not resolved.
fn callsign(field: &CallsignField) -> Option<String> {
    if field.callsign_kind == CallsignFieldKind::IsToken {
        return None;
    }
    let text = field.text.as_deref()?.trim();
    let callsign = text.trim_start_matches('<').trim_end_matches('>');
    (!callsign.is_empty() && !callsign.contains("...")).then(|| callsign.to_ascii_uppercase())
}
