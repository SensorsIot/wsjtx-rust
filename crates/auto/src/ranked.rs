//! What Auto alone reads of a RankedList and of its messages.

use wsjt_rust_qso::ranked_list::{messages_of, sender};
use wsjt_rust_qso::{callsign_callable, Activity};
use wsjt_rust_ranking::band_picture::{DecodedMessage, PayloadFields};
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};

/// The callsign of the station a message names to be called; none where the QSO would call nobody
/// on it ('CL-010-01'), which takes no DXpedition message either.
pub(crate) fn callable(
    message: &DecodedMessage,
    activity: Activity,
    own_callsign: &str,
) -> Option<String> {
    if matches!(message.fields, Some(PayloadFields::Dxpedition(_))) {
        return None;
    }
    let own_callsign = own_callsign.trim().to_ascii_uppercase();
    sender(message).filter(|callsign| {
        *callsign != own_callsign && callsign_callable(activity, &own_callsign, callsign)
    })
}

/// The message of a station's newest period in a list, where that is after `since_ms`; of several
/// the one that stands first.
pub(crate) fn newer_message<'a>(
    list: &'a RankedList,
    callsign: &'a str,
    since_ms: i64,
) -> Option<&'a DecodedMessage> {
    messages_of(list, callsign)
        .filter(|message| message.period_start_ms > since_ms)
        // The first of equal ones: min_by_key gives it, max_by_key the last.
        .min_by_key(|message| std::cmp::Reverse(message.period_start_ms))
}

/// The first RankedMessage of a list, whose station Auto calls, when it has a rank ('CL-039-05').
pub(crate) fn to_call(list: &RankedList) -> Option<&RankedMessage> {
    list.ranked_messages
        .first()
        .filter(|first| first.rank.is_some())
}

/// The same where that station calls the station and is another than the QSO's ('CL-039-36').
pub(crate) fn another_caller<'a>(list: &'a RankedList, other: &str) -> Option<&'a RankedMessage> {
    to_call(list).filter(|first| {
        first.result_kind == Some(RankingResultKind::CallsOwnCallsign)
            && sender(&first.decoded_message).as_deref() != Some(other)
    })
}

/// The signals of a station in a list: the frequencies of his decoded messages of its newest period
/// in it ('CL-039-09'), each once.
pub(crate) fn signals_of(list: &RankedList, callsign: &str) -> Vec<f64> {
    let newest_ms = messages_of(list, callsign)
        .map(|message| message.period_start_ms)
        .max();
    let mut signals_hz: Vec<f64> = Vec::new();
    for message in messages_of(list, callsign) {
        let hz = message.frequency_hz;
        if Some(message.period_start_ms) == newest_ms && !signals_hz.contains(&hz) {
            signals_hz.push(hz);
        }
    }
    signals_hz
}
