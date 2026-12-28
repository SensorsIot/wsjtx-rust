//! What Auto alone reads of a RankedList.

use wsjt_rust_qso::ranked_list::{messages_of, sender};
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};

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
