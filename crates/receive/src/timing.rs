//! What Receive finds of the timing of its band: the estimate from the OtherStations heard
//! ('CL-043-02'), and the evidence and the coarse correction from the rhythm of the
//! transmissions ('CL-043-04').

use crate::limits::coarse_rule::{AGREE_WITHIN_MS, FOUND_WITHIN_MS, UNDECODED_PERIODS};
use crate::limits::decoder_window::{FT4_BOUND_MS, FT8_BOUND_MS};
use crate::limits::estimate_limits::{
    MAX_DT_MS, MIN_SNR_DB, MIN_STATIONS, SAME_SIDE_PCT, SIDE_MARGIN_MS, WINDOW_SECONDS,
};
use crate::neighbours::{ClockCorrectionMs, OperatingMode, TimingEvidence};
use crate::seams::PassedTimeMs;
use crate::shack_clock::period_ms;

/// The OtherStations heard and the last period ends.
#[derive(Debug, Default)]
pub struct Timing {
    heard: Vec<Heard>,
    /// The last period ends, the latest at the end.
    ends: Vec<Ended>,
    /// The period ends since the latest coarse request, or since the start where there is none.
    ends_since_coarse: usize,
}

#[derive(Debug)]
struct Heard {
    /// In capitals.
    callsign: String,
    /// The DT on the PC clock.
    dt_ms: i64,
    at: PassedTimeMs,
}

#[derive(Debug, Clone, Copy)]
struct Ended {
    period_ms: i64,
    /// The rhythm's period start on the PC clock, of an undecoded period.
    undecoded_rhythm_ms: Option<i64>,
    /// The period was undecoded, and its rhythm beyond the bound at this period end.
    off: bool,
}

/// A period end.
#[derive(Debug, Clone, Copy)]
pub struct PeriodEnd {
    /// The OperatingMode of the period.
    pub mode: OperatingMode,
    /// The period start on the shack time.
    pub start_ms: i64,
    /// An OtherStation was decoded in it.
    pub decoded: bool,
    /// An OtherStation was heard in it.
    pub heard: bool,
    /// The rhythm's period start in its audio, on the PC clock; looked for where no OtherStation
    /// was decoded.
    pub rhythm_ms: Option<i64>,
    /// The clock correction at this moment.
    pub correction: ClockCorrectionMs,
    /// The moment.
    pub now: PassedTimeMs,
}

impl Timing {
    /// A new source begins.
    pub fn new_source(&mut self) {
        self.heard.clear();
    }

    /// An OtherStation is heard.
    pub fn station_heard(&mut self, callsign: &str, snr_db: i32, dt_ms: i64, at: PassedTimeMs) {
        self.forget(at);
        if snr_db >= MIN_SNR_DB {
            self.heard.push(Heard {
                callsign: callsign.to_ascii_uppercase(),
                dt_ms,
                at,
            });
        }
    }

    fn forget(&mut self, now: PassedTimeMs) {
        self.heard
            .retain(|heard| now.0 - heard.at.0 <= WINDOW_SECONDS * 1000);
    }

    /// What a period end tells, and the clock correction to ask for after it.
    pub fn period_end(&mut self, end: PeriodEnd) -> (TimingEvidence, Option<ClockCorrectionMs>) {
        self.forget(end.now);
        let undecoded = end.rhythm_ms.filter(|_| !end.decoded);
        let distance_ms = undecoded.map(|rhythm_ms| distance_ms(&end, rhythm_ms));
        let bound_ms = match end.mode {
            OperatingMode::Ft8 => FT8_BOUND_MS,
            OperatingMode::Ft4 => FT4_BOUND_MS,
        };
        let off = distance_ms.is_some_and(|distance| distance.abs() > bound_ms);
        if off {
            self.heard.clear();
        }
        if self.ends.len() == UNDECODED_PERIODS {
            self.ends.remove(0);
        }
        self.ends.push(Ended {
            period_ms: period_ms(end.mode),
            undecoded_rhythm_ms: undecoded,
            off,
        });
        self.ends_since_coarse = self.ends_since_coarse.saturating_add(1);
        let series = self.series_stands();
        let evidence = if end.decoded {
            TimingEvidence::StationDecoded
        } else if series && self.ends.iter().all(|end| end.off) {
            TimingEvidence::RhythmOff
        } else {
            TimingEvidence::NoEvidence
        };
        let coarse = distance_ms
            .filter(|distance| distance.abs() > bound_ms - FOUND_WITHIN_MS)
            .filter(|_| series && self.ends_since_coarse >= UNDECODED_PERIODS)
            .map(|distance| ClockCorrectionMs(end.correction.0 - distance));
        if coarse.is_some() {
            self.ends_since_coarse = 0;
            return (evidence, coarse);
        }
        let estimate = self.estimate(end.correction).filter(|_| end.heard);
        (evidence, estimate)
    }

    /// The last period ends ended undecoded periods of one length whose rhythm agrees.
    fn series_stands(&self) -> bool {
        let Some(last) = self.ends.last() else {
            return false;
        };
        let rhythms: Vec<i64> = self
            .ends
            .iter()
            .filter(|end| end.period_ms == last.period_ms)
            .filter_map(|end| end.undecoded_rhythm_ms)
            .collect();
        rhythms.len() == UNDECODED_PERIODS
            && rhythms.iter().all(|a| {
                rhythms
                    .iter()
                    .all(|b| nearer_way_round(a - b, last.period_ms).abs() <= AGREE_WITHIN_MS)
            })
    }

    /// The clock correction that puts the shack time in step with the OtherStations heard, where
    /// they are evidence.
    fn estimate(&self, correction: ClockCorrectionMs) -> Option<ClockCorrectionMs> {
        let mut observations: Vec<(&str, i64)> = self
            .heard
            .iter()
            .filter(|heard| (heard.dt_ms + correction.0).abs() <= MAX_DT_MS)
            .map(|heard| (heard.callsign.as_str(), heard.dt_ms))
            .collect();
        observations.sort_unstable();
        let mut votes: Vec<i64> = Vec::new();
        let mut rest = &observations[..];
        while let Some((callsign, _)) = rest.first() {
            let of_station = rest.partition_point(|(other, _)| other == callsign);
            let dts: Vec<i64> = rest[..of_station].iter().map(|(_, dt_ms)| *dt_ms).collect();
            votes.push(median(&dts));
            rest = &rest[of_station..];
        }
        if votes.len() < MIN_STATIONS {
            return None;
        }
        votes.sort_unstable();
        let on_side = |side: i64| {
            let beyond = |vote: &&i64| side * (**vote + correction.0) > SIDE_MARGIN_MS;
            votes.iter().filter(beyond).count()
        };
        let same_side = on_side(1).max(on_side(-1));
        (same_side * 100 >= SAME_SIDE_PCT * votes.len()).then(|| ClockCorrectionMs(-median(&votes)))
    }
}

/// How far the rhythm's period start lies from that of the shack time.
fn distance_ms(end: &PeriodEnd, rhythm_ms: i64) -> i64 {
    nearer_way_round(
        rhythm_ms + end.correction.0 - end.start_ms,
        period_ms(end.mode),
    )
}

/// A distance with whole periods not counted: at most half a period either way.
fn nearer_way_round(distance_ms: i64, period_ms: i64) -> i64 {
    let round = distance_ms.rem_euclid(period_ms);
    if 2 * round > period_ms {
        round - period_ms
    } else {
        round
    }
}

/// The median of sorted values; for an even number the floor of the mean of the middle two.
fn median(sorted: &[i64]) -> i64 {
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]).div_euclid(2)
    }
}
