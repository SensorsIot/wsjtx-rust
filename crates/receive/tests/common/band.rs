//! A band over several periods, and what the shack time is told of it: the stations heard, their
//! votes and the clock correction asked for (CL-007-13, CL-043-02).

#![allow(dead_code)]

use std::collections::BTreeMap;

use wsjt_rust_receive::OperatingMode;
use wsjt_rust_receive::{DecodedMessage, PayloadFields};

use super::period_ms;
use super::signal::{period, period_samples, signal, Mix, Signal, NOISE, RATE};

/// The audio of a band: noise, and signals in periods or at any sample.
pub struct Band {
    pub mode: OperatingMode,
    mix: Mix,
}

impl Band {
    /// This many periods of noise and a second more.
    pub fn new(mode: OperatingMode, periods: usize, seed: u64) -> Band {
        let samples = periods * period_samples(mode) + RATE;
        Band {
            mode,
            mix: Mix::noise(samples, NOISE, seed),
        }
    }

    /// A signal in period n.
    pub fn at(&mut self, n: usize, signal: &Signal) -> &mut Band {
        let start = (n * period_samples(self.mode)) as i64;
        self.mix.add(self.mode, start, signal);
        self
    }

    pub fn all_at(&mut self, n: usize, signals: &[Signal]) -> &mut Band {
        for s in signals {
            self.at(n, s);
        }
        self
    }

    /// A signal whose period starts at this many ms of the audio.
    pub fn starting_at_ms(&mut self, ms: i64, signal: &Signal) -> &mut Band {
        self.mix.add(self.mode, ms * RATE as i64 / 1000, signal);
        self
    }

    pub fn audio(self) -> Vec<f32> {
        self.mix.audio()
    }
}

/// Three stations whose transmissions start this long after the period start.
pub fn off(offset_ms: i64) -> Vec<Signal> {
    let calls = ["CQ SM5ABC JO89", "CQ EA4XYZ IN80", "CQ OE3ABC JN88"];
    let dt = offset_ms as f64 / 1000.0;
    let signals = calls.iter().enumerate();
    signals
        .map(|(n, text)| signal(text, 900.0 + 600.0 * n as f64).dt(dt))
        .collect()
}

pub fn wrong_crc(signals: Vec<Signal>) -> Vec<Signal> {
    signals.into_iter().map(Signal::undecodable).collect()
}

/// The audio of these periods, each made on its own: what a period's end cuts does not go on into
/// the next.
pub fn each_cut(mode: OperatingMode, each: &[Vec<Signal>]) -> Vec<f32> {
    let audio = each.iter().enumerate();
    audio
        .flat_map(|(n, signals)| period(mode, signals, 960 + n as u64))
        .collect()
}

/// These signals, off by `offset_ms`, for n periods without a cut.
pub fn going_on(mode: OperatingMode, n: usize, offset_ms: i64, signals: &[Signal]) -> Vec<f32> {
    let mut band = Band::new(mode, n, 970);
    for k in 0..=n as i64 {
        for s in signals {
            let at_start = Signal {
                dt: 0.0,
                ..s.clone()
            };
            band.starting_at_ms(k * period_ms(mode) + offset_ms, &at_start);
        }
    }
    band.audio()
}

/// The callsign a message names as the station heard, if any (CL-007-13).
pub fn heard(m: &DecodedMessage) -> Option<String> {
    let field = match m.fields.as_ref()? {
        PayloadFields::Standard(f) => &f.from_callsign,
        PayloadFields::FieldDay(f) => &f.from_callsign,
        PayloadFields::RttyRoundup(f) => &f.from_callsign,
        PayloadFields::Nonstandard(f) if f.cq => &f.full_callsign,
        _ => return None,
    };
    let is_callsign = field.callsign_kind == wsjt_rust_receive::CallsignFieldKind::IsCallsign;
    field.text.clone().filter(|_| is_callsign)
}

/// The median of whole ms, of an even count the floor of the mean of the middle two.
pub fn median(mut values: Vec<i64>) -> i64 {
    values.sort_unstable();
    let n = values.len();
    assert!(n > 0);
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]).div_euclid(2)
    }
}

/// The DT on the PC clock of a station heard: its dt in whole ms less the clock correction of its
/// period's first sample.
pub fn pc_dt_ms(m: &DecodedMessage, correction_ms: i64) -> i64 {
    (m.dt_s * 1000.0).round() as i64 - correction_ms
}

/// The votes of the stations these messages name, each message with the clock correction of its
/// period's first sample.
pub fn votes(messages: &[(DecodedMessage, i64)]) -> Vec<i64> {
    let mut stations: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for (m, correction) in messages {
        if let Some(callsign) = heard(m) {
            let dts = stations.entry(callsign.to_uppercase()).or_default();
            dts.push(pc_dt_ms(m, *correction));
        }
    }
    stations.into_values().map(median).collect()
}

/// The clock correction asked for by these votes.
pub fn request(votes: Vec<i64>) -> i64 {
    -median(votes)
}

/// The request from messages all of one clock correction.
pub fn request_of(messages: &[DecodedMessage], correction_ms: i64) -> i64 {
    let with: Vec<(DecodedMessage, i64)> = messages
        .iter()
        .map(|m| (m.clone(), correction_ms))
        .collect();
    request(votes(&with))
}
