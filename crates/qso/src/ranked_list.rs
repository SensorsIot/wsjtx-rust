//! Who sent a decoded message, and the messages of an OtherStation in a RankedList.

use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage, PayloadFields,
};
use wsjt_rust_ranking::RankedList;

/// The callsign of the OtherStation that sends a message, as ranking names it ('CL-039-02'): in
/// capitals and without the angle brackets of a hashed one.
pub fn sender(message: &DecodedMessage) -> Option<String> {
    match message.fields.as_ref()? {
        PayloadFields::FreeText(_) | PayloadFields::Telemetry(_) => None,
        PayloadFields::Standard(f) => field_callsign(&f.from_callsign),
        PayloadFields::RttyRoundup(f) => field_callsign(&f.from_callsign),
        PayloadFields::FieldDay(f) => field_callsign(&f.from_callsign),
        PayloadFields::EuVhf(f) => field_callsign(&f.from_callsign),
        PayloadFields::Dxpedition(f) => field_callsign(&f.hashed_callsign),
        PayloadFields::Nonstandard(f) if f.hash_second && !f.cq => {
            field_callsign(&f.hashed_callsign)
        }
        PayloadFields::Nonstandard(f) => field_callsign(&f.full_callsign),
    }
}

/// The decoded messages an OtherStation sent in the period of a list, without one of an earlier
/// period by which it waits; both RankedMessages of a DXpedition message give it.
pub fn messages_of<'a>(
    list: &'a RankedList,
    callsign: &'a str,
) -> impl Iterator<Item = &'a DecodedMessage> + 'a {
    let start_ms = list.period_decoded.period_start_ms;
    list.ranked_messages
        .iter()
        .map(|ranked| &ranked.decoded_message)
        .filter(move |message| {
            message.period_start_ms == start_ms && sender(message).as_deref() == Some(callsign)
        })
}

/// A callsign without the angle brackets of a hashed one, in capitals.
pub(crate) fn plain(callsign: &str) -> String {
    callsign
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_ascii_uppercase()
}

/// The callsign of a field; none for a token and for a hash that is not resolved.
fn field_callsign(field: &CallsignField) -> Option<String> {
    if field.callsign_kind == CallsignFieldKind::IsToken {
        return None;
    }
    let callsign = plain(field.text.as_deref()?);
    (!callsign.is_empty() && !callsign.contains("...")).then_some(callsign)
}
