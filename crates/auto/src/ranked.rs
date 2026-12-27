//! What Auto reads of a RankedList.

use std::cmp::{Ordering, Reverse};

use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};

use crate::message::sender;

#[cfg(test)]
mod tests;

/// The decoded messages a station sent in a list; both RankedMessages of a DXpedition message give
/// it.
pub(crate) fn messages_of<'a>(
    list: &'a RankedList,
    callsign: &'a str,
) -> impl Iterator<Item = &'a DecodedMessage> + 'a {
    list.ranked_messages
        .iter()
        .map(|ranked| &ranked.decoded_message)
        .filter(move |message| sender(message).as_deref() == Some(callsign))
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

/// The order of two ranked results under a contest ('CL-063-04').
pub(crate) fn contest_order(a: &RankedMessage, b: &RankedMessage) -> Ordering {
    let worth = |ranked: &RankedMessage| {
        let group = match ranked.result_kind {
            Some(RankingResultKind::CallsOwnCallsign) => 0,
            Some(RankingResultKind::Wanted) => 1,
            Some(RankingResultKind::Candidate) | None => 2,
        };
        let (multiplier, points) = ranked
            .contest_result
            .map_or((false, 0), |r| (r.new_multiplier, r.points.unwrap_or(0)));
        (
            group,
            Reverse(multiplier),
            Reverse(points),
            Reverse(ranked.decoded_message.snr_db),
            ranked.decoded_message.message_number,
        )
    };
    worth(a).cmp(&worth(b))
}
