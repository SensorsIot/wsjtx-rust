//! What Auto reads of a RankedList.

use std::cmp::{Ordering, Reverse};

use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};

use crate::message::sender;

#[cfg(test)]
mod tests;

/// Each callsign's first RankedMessage of a list, in the list's order: the one that counts
/// ('CL-039-05').
pub(crate) fn first_of_each_callsign(list: &RankedList) -> Vec<(usize, String)> {
    let mut firsts: Vec<(usize, String)> = Vec::new();
    for (place, ranked) in list.ranked_messages.iter().enumerate() {
        let Some(callsign) = sender(&ranked.decoded_message) else {
            continue;
        };
        if !firsts.iter().any(|(_, known)| *known == callsign) {
            firsts.push((place, callsign));
        }
    }
    firsts
}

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
            Some(RankingResultKind::Wanted) => 0,
            Some(RankingResultKind::CallsOwnCallsign) => 1,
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
        )
    };
    let (message_a, message_b) = (&a.decoded_message, &b.decoded_message);
    worth(a)
        .cmp(&worth(b))
        .then_with(|| message_a.frequency_hz.total_cmp(&message_b.frequency_hz))
        .then_with(|| sender(message_a).cmp(&sender(message_b)))
        .then_with(|| message_a.message_number.cmp(&message_b.message_number))
}
