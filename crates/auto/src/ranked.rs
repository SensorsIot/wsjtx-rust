//! What Auto alone reads of a RankedList and of its messages.

use wsjt_rust_qso::ranked_list::{messages_of, sender};
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingClass, RankingResultKind};

/// The first RankedMessage of a list, whose OtherStation Auto calls when its class lets it
/// ('CL-039-05').
pub(crate) fn to_call(list: &RankedList) -> Option<&RankedMessage> {
    list.ranked_messages
        .first()
        .filter(|first| first.ranking_class.is_some_and(RankingClass::may_be_called))
}

/// The same where that OtherStation waits for an answer and is another than the QSO's
/// ('CL-039-36').
pub(crate) fn another_caller<'a>(list: &'a RankedList, other: &str) -> Option<&'a RankedMessage> {
    to_call(list).filter(|first| {
        is_caller(first) && sender(&first.decoded_message).as_deref() != Some(other)
    })
}

/// Whether a RankedMessage is of the group of callers ('CL-039-40').
pub(crate) fn is_caller(ranked: &RankedMessage) -> bool {
    ranked.result_kind == Some(RankingResultKind::CallsOwnCallsign)
}

/// Keep clear of every signal of the OtherStation in the period of the list, even if only one was
/// ranked.
pub(crate) fn signals_of(list: &RankedList, callsign: &str) -> Vec<f64> {
    let mut signals_hz: Vec<f64> = Vec::new();
    for message in messages_of(list, callsign) {
        let hz = message.frequency_hz;
        if !signals_hz.contains(&hz) {
            signals_hz.push(hz);
        }
    }
    signals_hz
}
