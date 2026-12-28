//! What the retained spots tell the station ('CL-039-20').
//!
//! Of the spots of one receiver on one band and in one OperatingMode only the newest is held:
//! while an older one counts, the newest does too, and only the newest is ever given out.

use std::collections::HashMap;

use crate::limits::psk_spot_limits::{HEARD_MAX, HEARD_WINDOW_SECONDS, MAX_FIELD_LENGTH};
use crate::neighbours::OperatingMode;
use crate::port::PSKSpot;

/// The band and the OperatingMode a spot names.
type Place = (Option<String>, Option<OperatingMode>);

/// What is kept of a spot beside its receiver and its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heard {
    pub seconds: i64,
    pub snr_db: Option<i32>,
    pub grid_square: Option<String>,
}

#[derive(Default)]
pub(crate) struct KeptSpots {
    /// The spots of the shack's callsign, by receiver.
    of_shack: HashMap<String, HashMap<Place, Heard>>,
    /// The times of the spots of other callsigns that the QSO's other station received.
    of_others_at_other_station: HashMap<Place, i64>,
}

impl KeptSpots {
    /// Keeps a spot that is used and drops any other.
    pub(crate) fn take(
        &mut self,
        spot: PSKSpot,
        callsign: &str,
        other_callsign: Option<&str>,
        now_seconds: i64,
    ) {
        let heard = Heard {
            seconds: spot.sent_seconds.min(now_seconds),
            snr_db: spot.snr_db,
            grid_square: spot.receiver_grid_square,
        };
        let place = (spot.band, spot.operating_mode);
        if spot.heard_callsign == callsign {
            if !self.of_shack.contains_key(&spot.receiver) {
                self.make_room(now_seconds);
            }
            let of_receiver = self.of_shack.entry(spot.receiver).or_default();
            let is_newest = of_receiver
                .get(&place)
                .is_none_or(|newest| heard.seconds >= newest.seconds);
            if is_newest {
                of_receiver.insert(place, heard);
            }
        } else if other_callsign == Some(spot.receiver.as_str()) {
            let newest = self
                .of_others_at_other_station
                .entry(place)
                .or_insert(heard.seconds);
            *newest = heard.seconds.max(*newest);
        }
    }

    /// Makes room for one more receiver of the shack's callsign.
    fn make_room(&mut self, now_seconds: i64) {
        if self.of_shack.len() < HEARD_MAX {
            return;
        }
        self.of_shack
            .retain(|_, spots| spots.values().any(|s| is_recent(s.seconds, now_seconds)));
        if self.of_shack.len() < HEARD_MAX {
            return;
        }
        let oldest = self
            .of_shack
            .iter()
            .min_by_key(|(receiver, spots)| {
                (spots.values().map(|s| s.seconds).max(), receiver.as_str())
            })
            .map(|(receiver, _)| receiver.clone());
        if let Some(receiver) = oldest {
            self.of_shack.remove(&receiver);
        }
    }

    pub(crate) fn forget_all(&mut self) {
        *self = Self::default();
    }

    /// Forgets what the QSO's other station received of other stations.
    pub(crate) fn forget_other_station(&mut self) {
        self.of_others_at_other_station.clear();
    }

    /// The receivers at which a spot of the shack's callsign counts, each with the newest.
    pub(crate) fn heard_by<'a>(
        &'a self,
        place: &'a Place,
        now_seconds: i64,
    ) -> impl Iterator<Item = (&'a String, &'a Heard)> {
        self.of_shack.keys().filter_map(move |receiver| {
            let heard = self.heard_at(receiver, place, now_seconds)?;
            Some((receiver, heard))
        })
    }

    /// The newest counting spot of the shack's callsign at a receiver.
    pub(crate) fn heard_at(
        &self,
        receiver: &str,
        place: &Place,
        now_seconds: i64,
    ) -> Option<&Heard> {
        let heard = self.of_shack.get(receiver)?.get(place)?;
        (counts_at(place) && is_recent(heard.seconds, now_seconds)).then_some(heard)
    }

    /// A spot of another callsign counts at the QSO's other station.
    pub(crate) fn other_station_hears_others(&self, place: &Place, now_seconds: i64) -> bool {
        counts_at(place)
            && self
                .of_others_at_other_station
                .get(place)
                .is_some_and(|&seconds| is_recent(seconds, now_seconds))
    }
}

/// Without a band none counts.
fn counts_at(place: &Place) -> bool {
    place.0.is_some()
}

fn is_recent(seconds: i64, now_seconds: i64) -> bool {
    now_seconds.saturating_sub(seconds) < HEARD_WINDOW_SECONDS
}

/// A callsign whose spots PSK Reporter may be asked for.
pub(crate) fn may_be_asked_for(callsign: &str) -> bool {
    (1..=MAX_FIELD_LENGTH).contains(&callsign.len())
        && callsign
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'/')
}
